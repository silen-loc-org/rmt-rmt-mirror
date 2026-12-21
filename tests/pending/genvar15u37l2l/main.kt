class Holder {
    var <T> List<T>.first: T
        get() = this[0]
        set(value) {
            println(value)
        }

    fun bump(xs: List<String>) {
        xs.first = "b"
    }
}

fun main() {
    val h = Holder()
    h.bump(listOf("a", "c"))
    println(h.run { listOf(1, 2).first })
}
