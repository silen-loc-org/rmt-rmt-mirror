object H {
    internal fun pvd(it: String): Pair<String, List<Pair<String, String?>>> =
        with(it.split(";").mapNotNull { it.trim().takeIf(String::isNotEmpty) }) {
            first() to drop(1).map {
                with(it.split("=")) {
                    first() to if (size == 1) null else drop(1).joinToString("=").removeSurrounding("\"")
                }
            }
        }
}

fun main() {
    println(H.pvd("a;b=c"))
}
