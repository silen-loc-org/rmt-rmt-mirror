fun join(vararg parts: Int, sep: String = ","): String = parts.joinToString(sep)

fun main() {
    println(join())
    val s = join()
    println(s)
    println(join(1, 2))
}
