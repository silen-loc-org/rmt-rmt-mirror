sealed interface SR<in T> {
    fun matches(t: T): Boolean

    companion object
}

class Star<T> : SR<T> {
    override fun matches(t: T): Boolean = true
}

fun main() {
    val s: SR<String> = Star()
    println(s.matches("a"))
}
