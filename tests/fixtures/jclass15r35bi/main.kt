import java.io.File

interface Loader {
    fun load(path: String): String?
}

fun make(base: String): Loader = object : Loader {
    override fun load(path: String): String? = File(base, path).let { if (it.isUnder(base)) it.name else null }

    private fun File.isUnder(root: String): Boolean = name.startsWith(root)
}

fun main() {
    println(make("x").load("xy"))
}
