@DslMarker
annotation class HtmlDsl

@HtmlDsl
class Tag(val name: String) {
    private val attrs = LinkedHashMap<String, String>()
    private val children = ArrayList<Any>()

    fun attr(k: String, v: String) {
        attrs[k] = v
    }

    operator fun String.unaryPlus() {
        children += this
    }

    fun tag(name: String, block: Tag.() -> Unit = {}): Tag {
        val t = Tag(name)
        t.block()
        children += t
        return t
    }

    fun render(indent: Int = 0): String {
        val pad = "  ".repeat(indent)
        val a = attrs.entries.joinToString("") { (k, v) -> " $k=\"$v\"" }
        val sb = StringBuilder("$pad<$name$a>")
        val inline = children.all { it is String }
        if (inline) {
            sb.append(children.joinToString(""))
            sb.append("</$name>")
        } else {
            for (c in children) {
                if (c is Tag) sb.append("\n").append(c.render(indent + 1))
                else sb.append("\n$pad  ").append(c)
            }
            sb.append("\n$pad</$name>")
        }
        return sb.toString()
    }

    fun count(): Int = children.sumOf { if (it is Tag) 1 + it.count() else 0 }
}

fun html(block: Tag.() -> Unit): Tag = Tag("html").apply(block)

fun Tag.body(block: Tag.() -> Unit) = tag("body", block)

fun Tag.li(text: String) = tag("li") { +text }

fun Tag.ul(items: List<String>, block: Tag.() -> Unit = {}) = tag("ul") {
    items.forEachIndexed { i, s ->
        tag("li") {
            attr("data-i", "$i")
            +s
        }
    }
    block()
}

fun Tag.table(rows: List<Map<String, Any>>, cols: List<String>) = tag("table") {
    attr("cols", cols.size.toString())
    tag("tr") {
        for (c in cols) tag("th") { +c.uppercase() }
    }
    for (row in rows) {
        tag("tr") {
            cols.forEach { c ->
                val cell = row[c]
                tag("td") {
                    if (cell == null) +"-" else +cell.toString()
                }
            }
        }
    }
}

fun page(title: String, items: List<String>): Tag = html {
    attr("lang", "en")
    tag("head") {
        tag("title") { +title }
    }
    body {
        attr("class", "main")
        ul(items) {
            li("footer")
            tag("p") {
                attr("class", "note")
                +"items=${items.size}"
            }
        }
        table(
            listOf(mapOf("a" to 1, "b" to "x"), mapOf("a" to 22)),
            listOf("a", "b"),
        )
    }
}

fun nestedScopes(): String {
    val root = Tag("div")
    root.tag("section") {
        attr("id", "s1")
        tag("section") {
            attr("id", "s2")
            tag("span") { +"deep" }
        }
        +"after"
    }
    return root.render()
}

fun main() {
    val doc = page("Report", listOf("alpha", "beta"))
    println(doc.render())
    println("children=${doc.count()}")

    val small = html {
        body {
            li("only")
        }
    }
    println(small.render())
    println(nestedScopes())

    val lists = listOf(listOf("p", "q"), emptyList(), listOf("r"))
    val rendered = lists.mapIndexed { i, items ->
        Tag("root").ul(items) { attr("n", "$i") }.render(1)
    }
    rendered.forEach { println(it) }
}
