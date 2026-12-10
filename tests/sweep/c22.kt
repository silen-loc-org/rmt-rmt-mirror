// Tokenizer and evaluator for integer arithmetic: a recursive descent parser with an inner class and a Char classifier.
class Lexer(private val src: String) {
    private var pos = 0

    fun next(): String? {
        while (pos < src.length && src[pos] == ' ') pos++
        if (pos >= src.length) return null
        val c = src[pos]
        return when {
            c.isDigit() -> {
                val start = pos
                while (pos < src.length && src[pos].isDigit()) pos++
                src.substring(start, pos)
            }
            c in "+-*/()%" -> {
                pos++
                c.toString()
            }
            else -> throw IllegalArgumentException("bad char '$c' at $pos")
        }
    }

    fun all(): List<String> {
        val out = mutableListOf<String>()
        while (true) out.add(next() ?: break)
        return out
    }
}

class Parser(tokens: List<String>) {
    private val toks = tokens
    private var i = 0

    inner class Frame(val depth: Int) {
        fun describe(): String = "frame@$depth at token $i"
    }

    private fun peek(): String? = toks.getOrNull(i)

    private fun eat(): String = toks[i++]

    fun expr(): Int {
        var v = term()
        while (peek() == "+" || peek() == "-") {
            v = if (eat() == "+") v + term() else v - term()
        }
        return v
    }

    private fun term(): Int {
        var v = factor()
        while (peek() in listOf("*", "/", "%")) {
            v = when (eat()) {
                "*" -> v * factor()
                "/" -> v / factor()
                else -> v % factor()
            }
        }
        return v
    }

    private fun factor(): Int {
        val t = eat()
        if (t == "(") {
            val v = expr()
            check(eat() == ")") { "expected )" }
            return v
        }
        if (t == "-") return -factor()
        return t.toInt()
    }

    fun frame(depth: Int): Frame = Frame(depth)
}

fun evaluate(src: String): Result<Int> = runCatching {
    val toks = Lexer(src).all()
    val p = Parser(toks)
    val v = p.expr()
    check(p.frame(0).describe().isNotEmpty())
    v
}

fun main() {
    val lexer = Lexer("12+(3*4)-x")
    println(runCatching { lexer.all() }.exceptionOrNull()?.message)
    println(Lexer(" 7 * (2 + 3) ").all())
    println(Lexer("100/7%4").all())

    val inputs = listOf("1 + 2 * 3", "(1 + 2) * 3", "100 / 7 % 4", "-(4 - 10) * 2", "2 * (3", "8 / 0", "9 ? 1")
    for (src in inputs) {
        val r = evaluate(src)
        println("$src => " + r.fold({ "value $it" }, { "error ${it::class.simpleName}" }))
    }

    val p = Parser(listOf("6", "*", "7"))
    println(p.expr())
    println(p.frame(3).describe())
    println(p.frame(1).depth + 1)
    println(listOf('0', '9', 'a', ' ').map { it.isDigit() })
    println(evaluate("((((5))))").getOrNull())
    println(evaluate("1-2-3").getOrNull())
    println(evaluate("2*3+4*5").getOrNull())
    println(evaluate("").isFailure)
}
