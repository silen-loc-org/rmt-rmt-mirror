interface Repo<T> { fun all(): List<T>; fun count() = all().size }
class Mem(private val xs: List<String>) : Repo<String> { override fun all() = xs }
fun main() { println(Mem(listOf("a", "b")).count()) }
