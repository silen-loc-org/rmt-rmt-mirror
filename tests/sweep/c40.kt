// Pipeline of stages: an object expression implementing two interfaces, `also`/`let` builders, a generic class with a bound, and a fold over nested lists.
interface Stage<in I, out O> {
    fun run(input: I): O
}

interface Named {
    val name: String
}

class Scale(private val k: Int) : Stage<Int, Int>, Named {
    override val name: String = "scale$k"
    override fun run(input: Int): Int = input * k
}

class Offset(private val d: Int) : Stage<Int, Int> {
    override fun run(input: Int): Int = input + d
}

class Pipeline<T : Any>(private val stages: List<Stage<T, T>>) {
    fun run(input: T): T = stages.fold(input) { acc, s -> s.run(acc) }

    fun names(): List<String> = stages.map { if (it is Named) it.name else it::class.simpleName ?: "anon" }

    fun then(next: Stage<T, T>): Pipeline<T> = Pipeline(stages + next)
}

fun counting(): Pair<Stage<Int, Int>, () -> Int> {
    var calls = 0
    val stage = object : Stage<Int, Int>, Named {
        override val name: String = "count"
        override fun run(input: Int): Int {
            calls++
            return input
        }
    }
    return stage to { calls }
}

fun flatSum(nested: List<List<Int>>): Int = nested.fold(0) { acc, row -> acc + row.sum() }

fun main() {
    val base = Pipeline(listOf(Scale(3), Offset(-2)))
    println(base.run(5))
    println(base.names())

    val (counter, calls) = counting()
    val extended = base.then(counter).then(Offset(10))
    println(extended.run(1))
    println(extended.run(2))
    println("calls=${calls()}")
    println(extended.names())

    val stageFromLambda = object : Stage<Int, Int> {
        override fun run(input: Int): Int = if (input < 0) 0 else input
    }
    println(Pipeline(listOf(stageFromLambda, Scale(2))).run(-7))
    println(Pipeline(listOf(stageFromLambda, Scale(2))).run(7))

    val strings = Pipeline<String>(
        listOf(
            object : Stage<String, String> {
                override fun run(input: String): String = input.trim()
            },
            object : Stage<String, String>, Named {
                override val name: String = "upper"
                override fun run(input: String): String = input.uppercase()
            },
        ),
    )
    println(strings.run("  mixed Case ").also { println("len=${it.length}") })
    println(strings.names())

    val nested = listOf(listOf(1, 2), listOf(3), emptyList(), listOf(4, 5, 6))
    println(flatSum(nested))
    println(nested.map { it.size }.also { println("sizes=$it") }.max())
    val built = nested.flatten().let { flat ->
        val evens = flat.filter { it % 2 == 0 }
        evens.map { it * it }
    }
    println(built)
    println(nested.filter { it.isNotEmpty() }.joinToString(" / ") { row -> row.joinToString(",") })
    println(Scale(4).run(Offset(1).run(0)))
}
