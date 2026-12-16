//! Task 8 (wave 2): WebGPU DOM facade ↔ device message split.
//!
//! The facade (DOM bindings) only builds `WgpuCommand`s; the device executes
//! them against the resource arena. These tests observe the split through the
//! public JS surface: recorded commands submitted through the message layer
//! mutate device buffer state, which is read back with `mapAsync` /
//! `getMappedRange`. The message boundary itself (a queued command does not
//! touch the arena until the device drains) is unit-tested in `dom_webgpu`.
//!
//! PENDING_VERIFY: cargo test -p megi-js --features js --test webgpu_split_tests

// PENDING_VERIFY: cargo test -p megi-js --features js --test webgpu_split_tests
#![cfg(feature = "js")]

use megi_js::runtime::JsRuntime;

fn performance_runtime() -> JsRuntime {
    let mut rt = JsRuntime::new().expect("runtime");
    rt.set_performance_profile(true);
    rt
}

#[test]
fn dispatched_command_mutates_device_buffer_state() {
    let mut rt = performance_runtime();
    let _ = rt
        .eval(
            "
            var gpuResult = '';
            navigator.gpu.requestAdapter().then(function(adapter) {
                return adapter.requestDevice();
            }).then(function(device) {
                var input = new Uint32Array([2, 4, 6, 8]);
                var inBuf = device.createBuffer({
                    size: input.byteLength,
                    usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST
                });
                var outBuf = device.createBuffer({
                    size: input.byteLength,
                    usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_SRC
                });
                var readBuf = device.createBuffer({
                    size: input.byteLength,
                    usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST
                });
                device.queue.writeBuffer(inBuf, 0, input);
                var module = device.createShaderModule({
                    code: '@group(0) @binding(0) var<storage, read> in_buf: array<u32>;\\n' +
                          '@group(0) @binding(1) var<storage, read_write> out_buf: array<u32>;\\n' +
                          '@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id: vec3<u32>) {\\n' +
                          '  out_buf[id.x] = in_buf[id.x] * 2u + 1u;\\n' +
                          '}'
                });
                var pipeline = device.createComputePipeline({
                    layout: 'auto',
                    compute: { module: module, entryPoint: 'main' }
                });
                var bindGroup = device.createBindGroup({
                    layout: pipeline.getBindGroupLayout(0),
                    entries: [
                        { binding: 0, resource: { buffer: inBuf } },
                        { binding: 1, resource: { buffer: outBuf } }
                    ]
                });
                var encoder = device.createCommandEncoder();
                var pass = encoder.beginComputePass();
                pass.setPipeline(pipeline);
                pass.setBindGroup(0, bindGroup);
                pass.dispatchWorkgroups(4);
                pass.end();
                encoder.copyBufferToBuffer(outBuf, 0, readBuf, 0, input.byteLength);
                device.queue.submit([encoder.finish()]);
                return readBuf.mapAsync(GPUMapMode.READ).then(function() {
                    var view = new Uint32Array(readBuf.getMappedRange());
                    gpuResult = [view[0], view[1], view[2], view[3]].join(',');
                    readBuf.unmap();
                });
            });
            ",
            "webgpu_split_compute.js",
        )
        .expect("eval webgpu split compute");
    for _ in 0..8 {
        let _ = rt.run_microtasks();
    }
    assert_eq!(rt.eval("gpuResult", "read.js").unwrap(), "5,9,13,17");
}

#[test]
fn device_rejects_invalid_buffer_usage_through_the_message_reply() {
    let mut rt = performance_runtime();
    let _ = rt
        .eval(
            "
            var deviceError = '';
            navigator.gpu.requestAdapter().then(function(adapter) {
                return adapter.requestDevice();
            }).then(function(device) {
                try {
                    device.createBuffer({ size: 4, usage: 0 });
                } catch (e) {
                    deviceError = e.name + ':' + e.message;
                }
            });
            ",
            "webgpu_split_error.js",
        )
        .expect("eval webgpu split error");
    for _ in 0..4 {
        let _ = rt.run_microtasks();
    }
    assert_eq!(
        rt.eval("deviceError", "read.js").unwrap(),
        "RangeError:GPUBufferDescriptor.usage must be non-zero"
    );
}
