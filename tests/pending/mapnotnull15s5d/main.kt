class Holder {
    fun parse(value: String): List<String> =
        value.split(";").mapNotNull { it.trim().takeIf(String::isNotEmpty) }
}

fun parseTop(value: String): List<String> =
    value.split(";").mapNotNull { it.trim().takeIf(String::isNotEmpty) }

fun main() {
    println(Holder().parse("a; b;"))
    println(parseTop("a; b;"))
}
