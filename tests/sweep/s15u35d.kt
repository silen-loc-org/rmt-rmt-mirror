// Enum with constructor parameters and entry bodies: entry arguments that are calls and a default-free long.
fun weight(n: Int): Int = n * 10

enum class Unit2(val code: Int, val big: Long, val label: String) {
    SMALL(weight(1), 5L, "s") {
        override fun scale(x: Int): Int = x + code
    },
    LARGE(weight(3) + 1, 1L shl 40, "l") {
        override fun scale(x: Int): Int = x * code
    };

    abstract fun scale(x: Int): Int
}

fun main() {
    for (u in Unit2.values()) println("${u.name} ${u.code} ${u.big} ${u.label} ${u.scale(2)}")
}
