fun main() { val text = "the quick brown fox"; println(text.split(' ').map { it.replaceFirstChar { c -> c.uppercase() } }.joinToString(" ")) }
