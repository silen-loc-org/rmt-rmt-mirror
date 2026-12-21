class Holder {
    companion object {
        val <T : Comparable<T>> List<T>.maxOf2: T get() = this.maxOrNull()!!
        fun use(): Int = listOf(3, 9, 4).maxOf2
    }

    fun use2(): String = listOf("b", "a").maxOf2
}

fun main() {
    println(Holder.use())
    println(Holder().use2())
}
