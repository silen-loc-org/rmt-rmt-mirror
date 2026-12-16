fun nothingOrNull(flag: Boolean): Nothing? = if (flag) null else null

fun main() {
    val m: Nothing? = nothingOrNull(false)
    println(m ?: "replaced")
}
