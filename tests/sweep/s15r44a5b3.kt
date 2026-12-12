// Row 15r44a5b3: `@JvmStatic` on `val` and `var` properties of an interface's companion. The interface gets
// static forwarders (no `final`), the companion keeps its fields. A `const val` and a private property
// without `@JvmStatic` sit beside them.
interface Config {
    companion object {
        const val limit = 5
        private val base = 3

        @JvmStatic
        val version = 2

        @JvmStatic
        var label = "a"

        fun score(): Int = base + version
    }
}

fun main() {
    println(Config.version)
    Config.label = "b"
    println(Config.label)
    println(Config.score())
    println(Config.limit)
}
