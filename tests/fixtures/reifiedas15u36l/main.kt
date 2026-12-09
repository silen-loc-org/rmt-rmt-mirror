// `total.toInt() as T` in a reified inline function: a primitive value cast to the reified `T` of the call
// (`T = Int`) is the value itself, and the marker of a reified `T : Number` is cast to its bound.
inline fun <reified T : Number> conv(total: Double): T = total.toInt() as T

fun main() {
    val i: Int = conv(3.7)
    println(i)
    println(conv<Int>(9.5) + 1)
}
