fun a(line: String): Int = with(line.split(" ")) { size + 1 }

fun b(line: String): Int = line.split(" ").let { it.size + 2 }

fun c(line: String): Pair<String, String> =
    with(line.split(" ")) { Pair(get(0), get(1)) }

fun main() {
    println(a("x y"))
    println(b("x y"))
    println(c("x y"))
}
