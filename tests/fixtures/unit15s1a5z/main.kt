interface Storage {
    fun current(): String
    fun set(value: String)
}

fun w1(s: Storage) = with(s) {
    set("x")
}

fun main() {}
