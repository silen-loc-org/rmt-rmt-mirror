import java.net.URLDecoder.decode

fun formParametersFrom(target: String): Map<String, List<String>> = target
    .split("&")
    .filter { it.contains("=") }
    .map { it.split("=", limit = 2) }
    .map { decode(it[0], Charsets.UTF_8) to if (it.size > 1) decode(it[1], Charsets.UTF_8) else "" }
    .groupBy { it.first }
    .mapValues { it.value.map { it.second } }

fun main() {
    println(formParametersFrom("a=b&c=d&a=e"))
}
