annotation class Mark

@DslMarker
annotation class HtmlDsl

@Mark
@HtmlDsl
class Tag(val name: String) {
    private val children = ArrayList<String>()

    fun child(text: String): Tag {
        children += text
        return this
    }

    fun render(): String = "<$name>" + children.joinToString("") + "</$name>"
}

@Mark
class Plain {
    @Mark
    fun show(): String = "plain"
}

@HtmlDsl
class Scope {
    fun tag(name: String): Tag = Tag(name).child("x")
}

fun main() {
    println(Tag("p").child("a").render())
    println(Plain().show())
    println(Scope().tag("li").render())
    println("ok")
}
