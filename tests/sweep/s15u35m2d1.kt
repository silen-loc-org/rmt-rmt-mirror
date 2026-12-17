private var secret: Array<String> = arrayOf("s")
internal var inner: Array<String?> = arrayOf(null)
var top: Array<String> = arrayOf("t")
var other: String = "o"
val vals: Array<Int> = arrayOf(1)

fun size(): Int = top.size + secret.size + inner.size

fun main() {
    top = arrayOf("z")
    other = "q"
    secret = arrayOf("w")
    println(top[0] + other + vals[0] + size())
}
