fun find(values: List<String>, wanted: String): String? {
    values.forEach { v ->
        if (v == wanted) return v
    }
    return null
}

fun pick(ranges: List<String>, offered: List<Int>, match: (String, Int) -> Boolean): Int? {
    ranges.forEach { r ->
        offered.forEach { o ->
            if (match(r, o)) return o
        }
    }
    return null
}

fun main() {
    println(find(listOf("a", "b"), "b"))
    println(pick(listOf("x"), listOf(1, 2)) { _, o -> o == 2 })
}
