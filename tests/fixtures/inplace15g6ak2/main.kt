fun ByteArray.a() = String(this, Charsets.UTF_8)

fun b(x: ByteArray) = String(x, Charsets.UTF_8)

fun ByteArray.c(cs: java.nio.charset.Charset) = String(this, cs)

fun ByteArray.d() = String(this, 0, 2)

fun main() {
    val bytes = byteArrayOf(104, 105)
    println(bytes.a())
    println(b(bytes))
    println(bytes.c(Charsets.UTF_8))
    println(bytes.d())
}
