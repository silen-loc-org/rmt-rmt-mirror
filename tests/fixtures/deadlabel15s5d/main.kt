fun f(it: String): Pair<String, List<Pair<String, String?>>> =
    with(it.split(";").mapNotNull { it.trim().takeIf(String::isNotEmpty) }) {
        first() to drop(1).map {
            it.split("=").first() to null
        }
    }
fun main() { println(f("a;b=c")) }
