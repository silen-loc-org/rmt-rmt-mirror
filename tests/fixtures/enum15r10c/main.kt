enum class Mode {
    on,
    off;

    fun label(prefix: String): String = prefix + name

    fun next(): Int = ordinal + 1
}

fun main() {
    println(Mode.on.label("mode "))
    println(Mode.off.next())
}
