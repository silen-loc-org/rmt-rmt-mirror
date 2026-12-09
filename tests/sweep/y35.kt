// A small HTML-like DSL: lambdas with receivers nested in builders, apply, and a list of children.
class Tag(val name: String, private val attrs: MutableMap<String, String> = linkedMapOf()) {
    private val children = mutableListOf<Any>()

    fun attr(key: String, value: String) {
        attrs[key] = value
    }

    fun text(s: String) {
        children += s
    }

    fun tag(name: String, init: Tag.() -> Unit = {}): Tag {
        val t = Tag(name)
        t.init()
        children += t
        return t
    }

    fun render(indent: Int = 0): String {
        val pad = " ".repeat(indent)
        val attrText = attrs.entries.joinToString("") { " ${it.key}=\"${it.value}\"" }
        val inner = children.joinToString("") { c ->
            when (c) {
                is Tag -> "\n" + c.render(indent + 2)
                else -> c.toString()
            }
        }
        val close = if (children.any { it is Tag }) "\n$pad</$name>" else "</$name>"
        return "$pad<$name$attrText>$inner$close"
    }
}

fun html(init: Tag.() -> Unit): Tag = Tag("html").apply(init)

fun main() {
    val page = html {
        tag("head") {
            tag("title") { text("Demo") }
        }
        tag("body") {
            attr("class", "main")
            val items = listOf("one", "two")
            for ((i, it) in items.withIndex()) {
                tag("li") {
                    attr("id", "item$i")
                    text(it.uppercase())
                }
            }
            text("end")
        }
    }
    println(page.render())
    val short = Tag("p").apply { text("hi") }
    println(short.render())
    println(Tag("br").render())
}
