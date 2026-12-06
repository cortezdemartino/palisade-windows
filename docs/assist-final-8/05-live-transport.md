# Live file transport

File controls use the frozen palisade.assist.control version 2 envelope. The native parser validates fields by kind, safe sequences and exact grant/transfer/peer. An outbound control or binary frame is presented to trusted main with a one-use native permit. The app-owned DTLS peer transmits only after exact-payload verification. Hosted-page commands carry only the frozen extension IDs and status.

The inbound binary frame has a big-endian u32 index and up to 64 KiB of data. At most two 32 KiB private fragments cross the native IPC limit. Outbound frames carry up to 32 KiB. The file lane has an independent bounded input queue and waits for buffered output to drain. Input, clipboard and the reserved Stop lane keep separate dispatch capacity.
