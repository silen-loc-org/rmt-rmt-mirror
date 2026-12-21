class Holder {
    companion object {
        var <T> List<T>.lastT: T
            get() = this[size - 1]
            set(value) { println(value) }

        fun use(): String = listOf("a", "b").lastT
    }
}

fun main() {
    println(Holder.use())
    val list = mutableListOf("x", "y")
    with(Holder.Companion) {
        list.lastT = "z"
        println(list.lastT)
        println(listOf(1, 2).lastT + 1)
    }
}
