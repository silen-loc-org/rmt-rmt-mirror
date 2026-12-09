private var top = 3
    get() = field * 2

fun show() = top + 1

fun main() {
    println(show())
}
