// Generic companion extension properties: a getter with its own type parameter (`head2`), a `var` one with a setter
// (`lastT`) and a bounded one (`maxOf2`), used from the companion, from the class and from `with`.
class Holder {
    companion object {
        val <T> List<T>.head2: T get() = this[0]
        var <T> List<T>.lastT: T
            get() = this[size - 1]
            set(value) { println(value) }
        val <T : Comparable<T>> List<T>.maxOf2: T get() = this.maxOrNull()!!
        fun use(): String = listOf("a", "b").head2
        fun use2(): String = listOf("c", "d").lastT
        fun use3(): Int = listOf(3, 9, 4).maxOf2
    }

    fun use4(): String = listOf("x").head2
}

fun main() {
    println(Holder.use())
    println(Holder.use2())
    println(Holder.use3())
    println(Holder().use4())
    val list = mutableListOf("x", "y")
    with(Holder.Companion) {
        list.lastT = "z"
        println(list.lastT)
        println(listOf(1, 2, 3).head2 + 1)
        println(listOf("q").maxOf2)
    }
}
