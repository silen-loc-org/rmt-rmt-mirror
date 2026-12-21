class TagBuilder(val name: String) {
    private val attrs = LinkedHashMap<String, String>()
    private val children = mutableListOf<Any>()
    var text: String? = null

    fun attr(key: String, value: String) {
        attrs[key] = value
    }

    fun tag(child: String, block: TagBuilder.() -> Unit = {}) {
        val b = TagBuilder(child).apply(block)
        children += b
    }

    operator fun String.unaryPlus() {
        children += this
    }

    fun render(indent: Int = 0): String {
        val pad = " ".repeat(indent)
        val attrText = attrs.entries.joinToString("") { " ${it.key}=\"${it.value}\"" }
        val sb = StringBuilder()
        sb.append(pad).append('<').append(name).append(attrText).append('>')
        text?.let { sb.append(it) }
        if (children.isNotEmpty()) {
            sb.append('\n')
            for (c in children) {
                when (c) {
                    is TagBuilder -> sb.append(c.render(indent + 2)).append('\n')
                    is String -> sb.append(pad).append("  ").append(c).append('\n')
                    else -> error("bad child")
                }
            }
            sb.append(pad)
        }
        sb.append("</").append(name).append('>')
        return sb.toString()
    }
}

fun html(block: TagBuilder.() -> Unit): String = TagBuilder("html").apply(block).render()

class Config {
    var title = "untitled"
    var width: Int = 0
    var debug = false
    private val extras = mutableListOf<Pair<String, Any>>()

    fun extra(key: String, value: Any) {
        extras += key to value
    }

    fun summary(): String = buildString {
        append("title=").append(title)
        append(" width=").append(width)
        append(" debug=").append(debug)
        if (extras.isNotEmpty()) append(" extras=").append(extras.map { it.first })
    }
}

fun configure(block: Config.() -> Unit): Config = Config().apply(block)

class Request {
    val headers = mutableMapOf<String, String>()
    var body: String = ""
    private var method = "GET"

    fun method(m: String) = apply { method = m }
    fun header(k: String, v: String) = apply { headers[k] = v }
    fun send(): String = "$method ${headers.size} headers body=${body.length}"
}

fun request(url: String, init: Request.() -> Unit): String {
    val r = Request()
    r.init()
    return "$url -> ${r.send()}"
}

fun main() {
    val page = html {
        tag("head") {
            tag("title") { text = "Report" }
            tag("meta") { attr("charset", "utf-8") }
        }
        tag("body") {
            attr("class", "main")
            tag("h1") { +"Quarterly" }
            tag("ul") {
                for (i in 1..3) {
                    tag("li") { text = "item $i" }
                }
            }
            +"footer text"
        }
    }
    println(page)

    val cfg = configure {
        title = "demo"
        width = 80
        debug = true
        extra("theme", "dark")
        extra("retries", 3)
    }
    println(cfg.summary())
    println(configure { }.summary())

    println(request("/api") {
        method("POST")
        header("Accept", "json").header("X-Id", "7")
        body = "payload"
    })
    println(request("/ping") { })

    val counts = with(StringBuilder()) {
        repeat(3) { append(it) }
        length
    }
    println("counts=$counts")
    val listy = mutableListOf(3, 1, 2).also { it.sort() }.apply { add(9) }
    println(listy)
    val n = run {
        val a = 4
        a * a + listy.size
    }
    println(n)
    println(listOf("x", "y").let { it.joinToString("+") { s -> s.uppercase() } })
}
