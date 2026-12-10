// A tiny builder DSL: lambdas with receivers, nested builders, and a string rendering with indentation.
class Tag(val name: String) {
    private val attrs = LinkedHashMap<String, String>()
    private val kids = mutableListOf<Any>()

    fun attr(key: String, value: String) {
        attrs[key] = value
    }

    fun text(s: String) {
        kids.add(s)
    }

    fun tag(name: String, init: Tag.() -> Unit): Tag {
        val t = Tag(name)
        t.init()
        kids.add(t)
        return t
    }

    fun render(indent: Int = 0): String {
        val pad = "  ".repeat(indent)
        val head = if (attrs.isEmpty()) name else name + attrs.entries.joinToString("") { " ${it.key}=\"${it.value}\"" }
        val sb = StringBuilder("$pad<$head>\n")
        for (k in kids) {
            when (k) {
                is Tag -> sb.append(k.render(indent + 1))
                is String -> sb.append("$pad  $k\n")
                else -> error("unknown child")
            }
        }
        sb.append("$pad</$name>\n")
        return sb.toString()
    }
}

fun html(init: Tag.() -> Unit): Tag = Tag("html").apply(init)

fun Tag.list(vararg items: String) {
    tag("ul") {
        for (i in items) tag("li") { text(i) }
    }
}

class Table(private val cols: List<String>) {
    private val rows = mutableListOf<List<String>>()

    fun row(vararg cells: String): Table {
        require(cells.size == cols.size) { "expected ${cols.size} cells, got ${cells.size}" }
        rows.add(cells.toList())
        return this
    }

    fun widths(): List<Int> = cols.indices.map { i -> (listOf(cols[i]) + rows.map { it[i] }).maxOf { it.length } }
}

fun main() {
    val page = html {
        attr("lang", "en")
        tag("head") { tag("title") { text("demo") } }
        tag("body") {
            attr("class", "main")
            tag("h1") { text("Hello") }
            list("one", "two")
            tag("p") {
                text("end")
            }
        }
    }
    print(page.render())
    val t = Table(listOf("name", "qty")).row("apple", "3").row("kiwi", "12")
    println(t.widths())
    try {
        t.row("only")
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    val counter = run {
        var n = 0
        Tag("x").apply { repeat(3) { tag("i") { n++ } } }
        n
    }
    println(counter)
}
