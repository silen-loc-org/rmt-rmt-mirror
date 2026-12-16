// Nothing? elvis in a String concatenation, as a template and as an append argument (row 15u49aaa).
fun nothingOrNull(flag: Boolean): Nothing? = if (flag) null else null

fun pick(s: String?): String = s ?: "dflt"

fun main() {
    val m: Nothing? = nothingOrNull(false)
    println(pick("a") + (m ?: "tail"))
    val sb = StringBuilder()
    sb.append(m ?: "app")
    println(sb.toString() + "|" + (m ?: "x"))
    println("t=" + (m ?: "tpl"))
}
