class Holder {
    companion object {
        val <T> List<T>.head2: T get() = this[0]
        fun use(): String = listOf("a", "b").head2
    }

    fun use2(): String = listOf("x").head2
}

fun main() {
    println(Holder.use())
    println(Holder().use2())
    println(listOf(1, 2, 3).run { with(Holder.Companion) { head2 } })
}
