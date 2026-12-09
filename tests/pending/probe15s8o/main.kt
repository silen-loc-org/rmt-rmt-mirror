fun p1(names: List<String>, other: String): Boolean {
    return names.all { name -> name.trim() == other.trim() }
}

fun p2(names: List<String>, other: String): Boolean {
    return names.all { name ->
        name.trim() == other
            .trim()
    }
}

fun p3(names: List<String>, other: String): Boolean {
    return names.all { name ->
        name.trim() == other.trim()
            .trim()
    }
}

fun main() {
    println(p1(listOf("x"), " x "))
    println(p2(listOf("x"), " x "))
    println(p3(listOf("x"), " x "))
}
