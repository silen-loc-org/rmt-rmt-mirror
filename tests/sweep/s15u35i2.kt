// Calls with an empty vararg and a defaulted parameter after it: the line of the call is marked at the default.
fun join(vararg parts: Int, sep: String = ","): String = parts.joinToString(sep)

fun count(vararg xs: String, scale: Int = 2): Int = xs.size * scale

fun main() {
    println(join())
    val s = join()
    println(s)
    println(join(1, 2))
    println(join(sep = "; "))
    println(join(3, sep = "|"))
    println(count())
    val c = count()
    println(c + count("a"))
    println(join())
}
