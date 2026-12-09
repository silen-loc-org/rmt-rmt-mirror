fun main() { val t: String? = "abc"; println(t?.length); val s: String? = null; println(s?.length); println(t?.length ?: -1); println(s?.length ?: 7) }
