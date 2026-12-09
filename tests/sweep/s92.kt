fun main() { val n: String? = null; try { println(n!!.length) } catch (e: NullPointerException) { println("npe") } }
