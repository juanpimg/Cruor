//! WebGPU resource arena and `navigator.gpu` installation for the native
//! VM (buffers, shaders, pipelines, recorded commands).
//!
//! Servo Book: <https://book.servo.org/design-documentation/webgpu.html>.
//! The DOM implementation runs on the content timeline: it turns JS
//! descriptors into [`WgpuCommand`] messages and never touches the arena.
//! [`WgpuDevice`] is the device timeline: it owns the arena and executes the
//! commands (CPU/WGSL today, a real GPU backend later). `submit` is the queue
//! timeline: recorded command buffers replay in order.

use std::sync::mpsc;

use super::Vm;
use super::heap::Heap;
use super::value::{ObjId, Value};
use super::webgpu_wgsl::{BufferBytes, WgslProgram};

pub(super) const MAX_GPU_BUFFERS: usize = 256;
pub(super) const MAX_GPU_BUFFER_BYTES: usize = 64 * 1024 * 1024;

/// Owned GPU storage buffer bytes.
#[derive(Clone, Debug)]
pub(super) struct GpuBufferData {
    pub bytes: Vec<u8>,
    pub mapped: bool,
    pub destroyed: bool,
    /// Live getMappedRange views: (ArrayBuffer object, byte offset, byte
    /// size). Writes land in the buffer on unmap (copy-back, since VM
    /// typed arrays do not share storage with the GPU buffer).
    pub mapped_views: Vec<(ObjId, usize, usize)>,
}

impl BufferBytes for GpuBufferData {
    fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.bytes
    }
}

/// One recorded command inside a finished command buffer.
#[derive(Clone, Debug)]
pub(super) enum RecordedCommand {
    Dispatch {
        pipeline_id: usize,
        bind_groups: Vec<(u32, usize)>,
        x: u32,
        y: u32,
        z: u32,
    },
    CopyBuffer {
        src_id: usize,
        src_offset: usize,
        dst_id: usize,
        dst_offset: usize,
        size: usize,
    },
}

/// Reply channel of one device command: the facade receives the device result.
pub(super) type Reply<T> = mpsc::Sender<Result<T, String>>;

/// Content-timeline messages sent to the WebGPU device.
///
/// The DOM facade builds these from JS descriptors; only [`WgpuDevice`]
/// mutates the resource arena in response.
pub(super) enum WgpuCommand {
    CreateBuffer {
        desc: BufferDesc,
        reply: Reply<usize>,
    },
    CreateShader {
        code: String,
        reply: Reply<usize>,
    },
    CreatePipeline {
        shader_id: usize,
        entry_point: String,
        reply: Reply<usize>,
    },
    CreateBindGroup {
        bindings: Vec<(u32, usize)>,
        reply: Reply<usize>,
    },
    CreateEncoder {
        reply: Reply<usize>,
    },
    /// Record one command into `encoder_id` (device work happens on submit).
    Record(usize, RecordedCommand),
    FinishEncoder {
        encoder_id: usize,
        reply: Reply<usize>,
    },
    WriteBuffer {
        buffer_id: usize,
        offset: usize,
        data: Vec<u8>,
        reply: Reply<()>,
    },
    Submit {
        command_buffer_ids: Vec<usize>,
        reply: Reply<()>,
    },
}

/// Validated `GPUBufferDescriptor` fields carried by [`WgpuCommand`].
#[derive(Clone, Copy)]
pub(super) struct BufferDesc {
    pub size: usize,
    pub usage: u32,
    pub mapped_at_creation: bool,
}

/// Device-timeline executor: drains the mailbox against the resource arena.
pub(super) struct WgpuDevice;

impl WgpuDevice {
    /// Executes every queued command in order.
    pub(super) fn drain(store: &mut WebGpuStore) {
        while let Ok(command) = store.inbox.try_recv() {
            Self::execute(store, command);
        }
    }

    fn execute(store: &mut WebGpuStore, command: WgpuCommand) {
        match command {
            WgpuCommand::CreateBuffer { desc, reply } => {
                let _ = reply.send(store.create_buffer_raw(
                    desc.size,
                    desc.usage,
                    desc.mapped_at_creation,
                ));
            }
            WgpuCommand::CreateShader { code, reply } => {
                let result = super::webgpu_wgsl::parse_wgsl(&code).map(|program| {
                    let id = store.shaders.len();
                    store.shaders.push(program);
                    id
                });
                let _ = reply.send(result);
            }
            WgpuCommand::CreatePipeline {
                shader_id,
                entry_point,
                reply,
            } => {
                let id = store.pipelines.len();
                store.pipelines.push((shader_id, entry_point));
                let _ = reply.send(Ok(id));
            }
            WgpuCommand::CreateBindGroup { bindings, reply } => {
                let id = store.bind_groups.len();
                store.bind_groups.push(bindings);
                let _ = reply.send(Ok(id));
            }
            WgpuCommand::CreateEncoder { reply } => {
                let id = store.encoders.len();
                store.encoders.push(Vec::new());
                let _ = reply.send(Ok(id));
            }
            WgpuCommand::Record(encoder_id, recorded) => {
                if let Some(commands) = store.encoders.get_mut(encoder_id) {
                    commands.push(recorded);
                }
            }
            WgpuCommand::FinishEncoder { encoder_id, reply } => {
                let commands = store
                    .encoders
                    .get_mut(encoder_id)
                    .map_or_else(Vec::new, std::mem::take);
                let id = store.command_buffers.len();
                store.command_buffers.push(commands);
                let _ = reply.send(Ok(id));
            }
            WgpuCommand::WriteBuffer {
                buffer_id,
                offset,
                data,
                reply,
            } => {
                let _ = reply.send(store.write_buffer_raw(buffer_id, offset, &data));
            }
            WgpuCommand::Submit {
                command_buffer_ids,
                reply,
            } => {
                let _ = reply.send(store.submit_raw(&command_buffer_ids));
            }
        }
    }
}

/// Per-realm WebGPU resource arena (device-timeline state) and its mailbox.
pub(super) struct WebGpuStore {
    pub buffers: Vec<GpuBufferData>,
    pub shaders: Vec<WgslProgram>,
    pub pipelines: Vec<(usize, String)>,
    pub bind_groups: Vec<Vec<(u32, usize)>>,
    pub command_buffers: Vec<Vec<RecordedCommand>>,
    pub encoders: Vec<Vec<RecordedCommand>>,
    /// Content-timeline sender used by the DOM facade.
    outbox: mpsc::Sender<WgpuCommand>,
    /// Device-timeline inbox drained by [`WgpuDevice::drain`].
    inbox: mpsc::Receiver<WgpuCommand>,
}

impl Default for WebGpuStore {
    fn default() -> Self {
        let (outbox, inbox) = mpsc::channel();
        Self {
            buffers: Vec::new(),
            shaders: Vec::new(),
            pipelines: Vec::new(),
            bind_groups: Vec::new(),
            command_buffers: Vec::new(),
            encoders: Vec::new(),
            outbox,
            inbox,
        }
    }
}

impl WebGpuStore {
    /// Queues one command without executing it (content timeline), so a
    /// facade can batch several commands before one [`WgpuDevice::drain`].
    pub(super) fn enqueue(&self, command: WgpuCommand) -> Result<(), String> {
        self.outbox
            .send(command)
            .map_err(|_| "WebGPU device is unavailable".to_owned())
    }

    /// Queues one command, runs the device and returns its reply.
    ///
    /// Callers only build messages; every state change happens in
    /// `WgpuDevice::execute`.
    pub(super) fn call<T>(
        &mut self,
        build: impl FnOnce(Reply<T>) -> WgpuCommand,
    ) -> Result<T, String> {
        let (reply, answer) = mpsc::channel();
        self.enqueue(build(reply))?;
        WgpuDevice::drain(self);
        answer
            .try_recv()
            .map_err(|_| "WebGPU device did not answer".to_owned())?
    }

    /// Queues a command without a reply, then runs the device.
    pub(super) fn send(&mut self, command: WgpuCommand) {
        if self.enqueue(command).is_ok() {
            WgpuDevice::drain(self);
        }
    }

    /// Legacy API wrapper: queues [`WgpuCommand::CreateBuffer`].
    pub(super) fn create_buffer(
        &mut self,
        size: usize,
        usage: u32,
        mapped_at_creation: bool,
    ) -> Result<usize, String> {
        self.call(|reply| WgpuCommand::CreateBuffer {
            desc: BufferDesc {
                size,
                usage,
                mapped_at_creation,
            },
            reply,
        })
    }

    fn create_buffer_raw(
        &mut self,
        size: usize,
        usage: u32,
        mapped_at_creation: bool,
    ) -> Result<usize, String> {
        if usage == 0 {
            return Err("GPUBufferDescriptor.usage must be non-zero".to_owned());
        }
        if self.buffers.len() >= MAX_GPU_BUFFERS {
            return Err("WebGPU buffer count limit exceeded".to_owned());
        }
        if size > MAX_GPU_BUFFER_BYTES {
            return Err("WebGPU buffer byte cap exceeded".to_owned());
        }
        let id = self.buffers.len();
        self.buffers.push(GpuBufferData {
            bytes: vec![0u8; size],
            mapped: mapped_at_creation,
            destroyed: false,
            mapped_views: Vec::new(),
        });
        Ok(id)
    }

    /// Legacy API wrapper: queues [`WgpuCommand::WriteBuffer`].
    pub(super) fn write_buffer(
        &mut self,
        id: usize,
        offset: usize,
        data: &[u8],
    ) -> Result<(), String> {
        self.call(|reply| WgpuCommand::WriteBuffer {
            buffer_id: id,
            offset,
            data: data.to_vec(),
            reply,
        })
    }

    fn write_buffer_raw(&mut self, id: usize, offset: usize, data: &[u8]) -> Result<(), String> {
        let Some(buf) = self.buffers.get_mut(id) else {
            return Err("invalid GPUBuffer handle".to_owned());
        };
        if buf.destroyed {
            return Err("GPUBuffer already destroyed".to_owned());
        }
        let end = offset
            .checked_add(data.len())
            .ok_or_else(|| "writeBuffer offset overflow".to_owned())?;
        if end > buf.bytes.len() {
            return Err("writeBuffer out of bounds".to_owned());
        }
        buf.bytes[offset..end].copy_from_slice(data);
        Ok(())
    }

    /// Legacy API wrapper: queues [`WgpuCommand::Submit`].
    pub(super) fn submit(&mut self, cmd_ids: &[usize]) -> Result<(), String> {
        self.call(|reply| WgpuCommand::Submit {
            command_buffer_ids: cmd_ids.to_vec(),
            reply,
        })
    }

    fn submit_raw(&mut self, cmd_ids: &[usize]) -> Result<(), String> {
        for &cid in cmd_ids {
            let cmds = self
                .command_buffers
                .get(cid)
                .cloned()
                .ok_or_else(|| "invalid GPUCommandBuffer handle".to_owned())?;
            for cmd in cmds {
                match cmd {
                    RecordedCommand::CopyBuffer {
                        src_id,
                        src_offset,
                        dst_id,
                        dst_offset,
                        size,
                    } => {
                        let slice = {
                            let src = self
                                .buffers
                                .get(src_id)
                                .ok_or_else(|| "invalid source buffer".to_owned())?;
                            let end = src_offset.saturating_add(size);
                            if src.destroyed || end > src.bytes.len() {
                                return Err("copyBufferToBuffer source out of bounds".to_owned());
                            }
                            src.bytes[src_offset..end].to_vec()
                        };
                        self.write_buffer_raw(dst_id, dst_offset, &slice)?;
                    }
                    RecordedCommand::Dispatch {
                        pipeline_id,
                        bind_groups,
                        x,
                        y,
                        z,
                    } => {
                        let (shader_id, entry_point) = self
                            .pipelines
                            .get(pipeline_id)
                            .ok_or_else(|| "invalid GPUComputePipeline".to_owned())?
                            .clone();
                        let program = self
                            .shaders
                            .get(shader_id)
                            .ok_or_else(|| "invalid GPUShaderModule".to_owned())?
                            .clone();
                        let mut bound = Vec::new();
                        for (group, bg_id) in bind_groups {
                            if let Some(bg) = self.bind_groups.get(bg_id) {
                                for &(binding, buf_id) in bg {
                                    bound.push((group, binding, buf_id));
                                }
                            }
                        }
                        super::webgpu_wgsl::execute_dispatch(
                            &program,
                            &entry_point,
                            &bound,
                            &mut self.buffers,
                            (x, y, z),
                        )?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// Installs `navigator.gpu` plus the `GPUBufferUsage`/`GPUMapMode` globals.
pub(super) fn install_webgpu(heap: &mut Heap, global_obj: ObjId, nav: ObjId) {
    let gpu = heap.alloc_object(None);
    for (name, id) in [
        ("requestAdapter", 710_u16),
        ("getPreferredCanvasFormat", 711),
    ] {
        let key = heap.intern(name);
        heap.set_prop(gpu, key, Value::NativeFunc(id));
    }
    let gpu_key = heap.intern("gpu");
    heap.set_prop(nav, gpu_key, Value::Obj(gpu));

    let usage_obj = heap.alloc_object(None);
    for (name, value) in [
        ("MAP_READ", 1_i32),
        ("MAP_WRITE", 2),
        ("COPY_SRC", 4),
        ("COPY_DST", 8),
        ("INDEX", 16),
        ("VERTEX", 32),
        ("UNIFORM", 64),
        ("STORAGE", 128),
        ("INDIRECT", 256),
        ("QUERY_RESOLVE", 512),
    ] {
        let key = heap.intern(name);
        heap.set_prop(usage_obj, key, Value::Int(value));
    }
    let usage_key = heap.intern("GPUBufferUsage");
    heap.set_prop(global_obj, usage_key, Value::Obj(usage_obj));

    let map_obj = heap.alloc_object(None);
    for (name, value) in [("READ", 1_i32), ("WRITE", 2)] {
        let key = heap.intern(name);
        heap.set_prop(map_obj, key, Value::Int(value));
    }
    let map_key = heap.intern("GPUMapMode");
    heap.set_prop(global_obj, map_key, Value::Obj(map_obj));
}

pub(super) fn set_num(heap: &mut Heap, obj: ObjId, name: &str, id: usize) {
    let key = heap.intern(name);
    heap.set_prop(obj, key, Value::Int(id as i32));
}

pub(super) fn set_method(heap: &mut Heap, obj: ObjId, name: &str, id: u16) {
    let key = heap.intern(name);
    heap.set_prop(obj, key, Value::NativeFunc(id));
}

pub(super) fn make_device(vm: &mut Vm) -> Value {
    let queue = vm.heap.alloc_object(None);
    set_method(&mut vm.heap, queue, "writeBuffer", 709);
    set_method(&mut vm.heap, queue, "submit", 708);
    let device = vm.heap.alloc_object(None);
    set_prop_obj(&mut vm.heap, device, "queue", queue);
    for (name, id) in [
        ("createBuffer", 713_u16),
        ("createShaderModule", 714),
        ("createComputePipeline", 715),
        ("createBindGroup", 716),
        ("createCommandEncoder", 700),
    ] {
        set_method(&mut vm.heap, device, name, id);
    }
    Value::Obj(device)
}

pub(super) fn set_prop_obj(heap: &mut Heap, obj: ObjId, name: &str, value: ObjId) {
    let key = heap.intern(name);
    heap.set_prop(obj, key, Value::Obj(value));
}
