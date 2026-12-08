fun a(s: String): String {
    var input = s
    var output = ""
    while (input.isNotBlank()) {
        input = input.drop(1)
        output += "x"
    }
    return output
}

fun b(s: String): String {
    var input = s
    while (input.isNotBlank()) {
        when {
            input.startsWith("a") -> input = input.removePrefix("a")
            else -> input = ""
        }
    }
    return input
}

fun main() {
    println(a("abc"))
    println(b("aab"))
}
