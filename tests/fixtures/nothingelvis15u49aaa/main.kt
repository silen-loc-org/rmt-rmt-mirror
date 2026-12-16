// Nothing? left of an elvis in a string concatenation: the elvis is a String, so the append takes String (row 15u49aaa).
fun nothingOrNull(flag: Boolean): Nothing? = if (flag) null else null

fun pick(s: String?): String = s ?: "dflt"

fun main() {
    val m: Nothing? = nothingOrNull(false)
    println(pick("a") + (m ?: "tail"))
}
