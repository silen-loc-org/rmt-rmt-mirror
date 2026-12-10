// also and apply builders: a mutable request config, a builder class, and chains with also and let.
class Request(val url: String) {
    val headers = LinkedHashMap<String, String>()
    var retries: Int = 0
    var timeoutMs: Long = 1000L
    val tags = mutableSetOf<String>()

    fun header(k: String, v: String): Request = apply { headers[k] = v }

    fun describe(): String =
        "$url retries=$retries timeout=$timeoutMs headers=${headers.size} tags=${tags.sorted()}"
}

class HtmlBuilder {
    private val lines = mutableListOf<String>()
    private var depth = 0

    fun line(text: String) {
        lines.add("  ".repeat(depth) + text)
    }

    fun tag(name: String, block: HtmlBuilder.() -> Unit) {
        line("<$name>")
        depth++
        block()
        depth--
        line("</$name>")
    }

    fun build(): String = lines.joinToString("\n")
}

fun html(block: HtmlBuilder.() -> Unit): String = HtmlBuilder().apply(block).build()

data class Stats(var min: Int = Int.MAX_VALUE, var max: Int = Int.MIN_VALUE, var n: Int = 0)

fun statsOf(xs: List<Int>): Stats = Stats().apply {
    for (x in xs) {
        if (x < min) min = x
        if (x > max) max = x
        n++
    }
}

fun main() {
    val req = Request("https://a.example")
        .header("accept", "text/plain")
        .apply {
            retries = 3
            timeoutMs = 250L
            tags += "fast"
        }
        .also { it.tags.add("retry") }
    println(req.describe())

    val seen = mutableListOf<String>()
    val len = "builder".also { seen.add("start:$it") }.length.also { seen.add("len:$it") }
    println(len)
    println(seen)

    val page = html {
        line("<!doctype html>")
        tag("body") {
            tag("ul") {
                for (i in 1..2) line("<li>item $i</li>")
            }
            line("<p>done</p>")
        }
    }
    println(page)

    println(statsOf(listOf(4, -2, 9, 0)))
    println(statsOf(emptyList()).n)

    val counts = mutableMapOf<String, Int>().apply {
        put("a", 1)
        merge("a", 5, Int::plus)
        getOrPut("b") { 7 }
    }
    println(counts)

    val sb = StringBuilder().apply {
        append("x=")
        append(3)
    }.also { it.append(';') }
    println(sb.toString())
}
