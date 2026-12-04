package p

fun StringBuilder.appendIf(condition: () -> Boolean, vararg toAppend: String): StringBuilder = apply {
    if (condition()) toAppend.forEach { append(it) }
}
fun StringBuilder.appendIfNotBlank(valueToCheck: String, vararg toAppend: String): StringBuilder =
    appendIf({ valueToCheck.isNotBlank() }, *toAppend)
fun String.quoted() = "\"$this\""
class Req(val method: String, val headers: List<Pair<String, String>>, val body: Any, val uri: String)

fun Req.toCurl(): String =
    StringBuilder("curl")
        .append(" -X $method")
        .appendIfNotBlank(body.toString(), " --data ${body.toString().quoted()}")
        .append(" \"$uri\"")
        .toString()
fun Req.toCurl2(): String =
    StringBuilder("curl")
        .append(" -X $method")
        .toString()
