fun html(block: StringBuilder.() -> Unit): String = StringBuilder().apply(block).toString()
fun main() { println(html { append("<b>"); append("x"); append("</b>") }) }
