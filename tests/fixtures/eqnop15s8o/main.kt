fun v1(names: List<String>, other: String): Boolean {
    return names.all { name ->
        name == other
            .trim()
    }
}

fun v2(names: List<String>, other: String): Boolean {
    return names.all { name -> name == other.trim() }
}

fun v4(names: List<String>, other: String): Boolean {
    return names.all { name ->
        name.trim() ==
            other.trim()
    }
}

fun v5(names: List<String>, other: String): Boolean {
    return names.all { name ->
        name ==
            other.trim()
    }
}

fun main() {
    println(v1(listOf("x"), " x "))
    println(v2(listOf("x"), " x "))
    println(v4(listOf("x"), " x "))
    println(v5(listOf("x"), " x "))
}
