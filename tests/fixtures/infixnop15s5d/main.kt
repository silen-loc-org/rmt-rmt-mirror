fun f(l: List<String>): Pair<String, List<Int>> =
    l.let {
        it.first() to it.map {
            it.length
        }
    }
fun main() { println(f(listOf("a"))) }
