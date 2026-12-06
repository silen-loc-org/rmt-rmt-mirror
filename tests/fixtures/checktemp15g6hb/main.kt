fun StringBuilder.appendIfNotBlank(valueToCheck: String, vararg toAppend: String): StringBuilder = this

fun g1(a: String, b: String): String =
    StringBuilder("curl")
        .append(" -X $a")
        .appendIfNotBlank(b, " --data ${b.length}")
        .append(" \"$a\"")
        .toString()

fun g2(a: String, b: String): String =
    StringBuilder("curl")
        .append(" -X $a")
        .appendIfNotBlank(b, " --data")
        .append(a)
        .toString()

fun g3(a: String, b: String): String =
    StringBuilder("curl")
        .appendIfNotBlank(b, " --data")
        .toString()
fun String.quoted2() = "\"$this\""
interface Body { val length: Long? }
private fun String.truncated(n: Int): String = this

fun h1(a: String, b: Body, n: Int): String =
    StringBuilder("curl")
        .appendIfNotBlank(b.toString(), " --data ${b.toString().truncated(n).quoted2()}")
        .append(" \"$a\"")
        .toString()

fun h2(a: String, b: Body, n: Int): String =
    StringBuilder("curl")
        .appendIfNotBlank(b.toString(), " --data")
        .append(" \"$a\"")
        .toString()

fun h3(a: String, b: Body, n: Int): String =
    StringBuilder("curl")
        .appendIfNotBlank(a, " --data ${a.truncated(n).quoted2()}")
        .append(" \"$a\"")
        .toString()

fun h4(a: String, b: Body, n: Int): String =
    StringBuilder("curl")
        .appendIfNotBlank(a, " --data")
        .append(" \"$a\"")
        .toString()

fun main() {
    println(g1("a", "b") + g2("a", "") + g3("a", "b"))
    val body = B()
    println(h1("a", body, 3).length + h2("a", body, 3).length + h3("a", body, 3).length + h4("a", body, 3).length)
}
class B : Body { override val length: Long? = null }
