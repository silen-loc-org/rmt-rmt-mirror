fun main() { val o = object : Comparator<String> { override fun compare(a: String, b: String) = a.length - b.length }; println(listOf("ccc", "a", "bb").sortedWith(o)) }
