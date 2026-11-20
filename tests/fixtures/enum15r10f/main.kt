enum class Mode {
    on,
    off;

    fun count(): Int = entries.size
}

fun main() {
    println(Mode.on.count())
}
