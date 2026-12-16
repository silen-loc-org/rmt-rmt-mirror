// Nothing? left of an elvis: the non-null path is Nothing, cast to the elvis type (row 15u49aa).
fun nothingOrNull(flag: Boolean): Nothing? = if (flag) null else null

fun pick(s: String?): String = s ?: "dflt"

fun main() {
    val m: Nothing? = nothingOrNull(false)
    println(m ?: "replaced")
    println(pick("a") + (m ?: "tail"))
    println(listOf(m ?: "in list", "z"))
}
