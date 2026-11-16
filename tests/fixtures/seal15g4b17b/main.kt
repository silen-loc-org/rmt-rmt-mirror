sealed class Mode {
    data object Memory : Mode()

    data object Stream : Mode()
}

fun main() {
    println(Mode.Memory)
    println(Mode.Stream == Mode.Stream)
}
