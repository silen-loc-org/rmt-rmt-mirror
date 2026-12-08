fun a(names: List<String>, requestHeaders: String): Boolean {
    return names.all { name ->
        name.trim() == requestHeaders
            .trim()
    }
}

fun b(names: List<String>, other: String): Boolean {
    return names.all { name -> name == other }
}

fun c(names: List<String>, other: String): Boolean {
    return names.all { name ->
        name == other.trim()
    }
}

fun main() {
    println(a(listOf("x"), " x "))
    println(b(listOf("x"), "x"))
    println(c(listOf("x"), " x "))
}
