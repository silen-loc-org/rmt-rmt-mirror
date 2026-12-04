package p

import java.nio.ByteBuffer
class Mem(val b: ByteArray)
fun create(body: ByteBuffer) = Mem(ByteArray(body.remaining()).also { body.get(it) })
