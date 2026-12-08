class Text(val value: String) {
    fun upper(): Text = Text(value.uppercase())
}

class Router {
    private fun Text.wrap(prefix: String, suffix: String): Text = Text(prefix + value + suffix)

    fun route(text: Text, prefix: String): Text {
        val first = text
        val result = text.upper()
            .wrap(prefix, first.value)
        return result
    }
}

fun main() {
    println(Router().route(Text("a"), "<").value)
}
