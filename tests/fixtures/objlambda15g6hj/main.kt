object Filters {
    val Catch = Catch { it.length }

    fun Catch(fn: (String) -> Int): (String) -> Int = { fn(it) + 1 }
}

fun main() {
    println(Filters.Catch("ab"))
}
