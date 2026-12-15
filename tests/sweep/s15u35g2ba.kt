// Row 15u35g2ba: a Kotlin fun interface whose method returns kotlin.Result is a class in kotlinc (INSTANCE, the
// mangled method, no box), named by its variable or by its position; a generic one over Int has a checkcast bridge.
fun interface Parse {
    fun parse(s: String): Result<Int>
}

fun interface Gen<T> {
    fun make(x: T): Result<String>
}

fun run(p: Parse, input: String): String {
    val r = p.parse(input)
    println(r.getOrNull())
    println(r.exceptionOrNull()?.message)
    return "run"
}

fun main() {
    val digits = Parse { s ->
        val n = s.toIntOrNull()
        if (n != null) Result.success(n * 2) else Result.failure(IllegalArgumentException("bad $s"))
    }
    println(digits.parse("21").getOrNull())
    println(run(Parse { s -> Result.success(s.length) }, "abc"))
    val offset = 7
    println(run(Parse { s -> Result.failure(IllegalStateException("no $s $offset")) }, "xy"))
    val g = Gen<Int> { x -> Result.success("g$x") }
    println(g.make(4).getOrNull())
    val h = Gen<String> { x -> Result.success("h$x") }
    println(h.make("z").getOrNull())
}
