with open('src/lib/i18n.tsx', 'r', encoding='utf-8') as f:
    lines = f.readlines()

# Remove line 111 (index 110) which has ;* not used *\
new_lines = []
for i, line in enumerate(lines):
    if i == 110:  # line 111 (0-indexed)
        # Skip this line
        continue
    new_lines.append(line)

with open('src/lib/i18n.tsx', 'w', encoding='utf-8') as f:
    f.writelines(new_lines)

print("Fixed i18n.tsx - removed problematic line")