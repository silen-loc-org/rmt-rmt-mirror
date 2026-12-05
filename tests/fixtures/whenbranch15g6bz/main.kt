open class Body
class Mem(val data: ByteArray) : Body()

fun a(n: Int): Body = Mem(ByteArray(n).also { it.size })

fun b(n: Int): Body = Mem(run { ByteArray(n) })

fun c(n: Int): Body = Mem(ByteArray(n + 1))

fun main() {
    println(a(2).javaClass)
    println(b(2).javaClass)
    println(c(2).javaClass)
}
