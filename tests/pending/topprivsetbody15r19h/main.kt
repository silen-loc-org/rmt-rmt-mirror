var custom: Int = 0
    private set(value) {
        field = value * 2
    }

fun bump() {
    custom = 5
}

fun main() {
    bump()
    println(custom)
}
